# godot.main.gd — la scène principale du moteur `godot` : elle ajoute le nœud du script à l'arbre, attend
# la fin de `run`, puis enregistre l'image de la fenêtre.
# Pourquoi : un script lancé par `--script` doit appeler `quit` lui-même, et une erreur avant cet appel
# laisse Godot tourner jusqu'au délai.
extends SceneTree


func _init():
	_play.call_deferred()


func _play():
	# Un programme que le script lance ne reçoit pas la bibliothèque préchargée.
	OS.unset_environment("LD_PRELOAD")
	# Sans pilote joignable, Godot dessine en silence par le processeur : la carte demandée doit l'être.
	if OS.get_environment("LMM_GPU") == "1":
		if RenderingServer.get_video_adapter_type() == RenderingDevice.DEVICE_TYPE_CPU:
			_stop("the graphics card was asked for and Godot could not use it: " + RenderingServer.get_video_adapter_name())
			return
		print("drawn by " + RenderingServer.get_video_adapter_name())
		# Recopier chaque image de la carte vers l'écran virtuel coûte 165 ms en 3840x2160 (mesure) : la
		# fenêtre est dessinée hors écran, et de nouveau détachée à chaque changement de taille.
		root.size_changed.connect(_off_screen, CONNECT_DEFERRED)
		_off_screen()
	var script = load("res://script.gd")
	if script == null or not script.can_instantiate():
		_stop("the script could not be loaded")
		return
	var node = script.new()
	if not node is Node or not node.has_method("run"):
		_stop("the script must start with `extends Node` (or a subclass) and define `func run():`")
		return
	root.add_child(node)
	var value = await node.run()
	await process_frame
	await process_frame
	await RenderingServer.frame_post_draw
	var status = root.get_texture().get_image().save_png(OS.get_environment("LMM_CAPTURE"))
	if status != OK:
		_stop("the image of the window could not be saved (error %d)" % status)
		return
	if value != null:
		print("LMM_RESULT: " + JSON.stringify(value))
	quit()


func _off_screen():
	var view = root.get_viewport_rid()
	RenderingServer.viewport_attach_to_screen(view, Rect2(), DisplayServer.INVALID_WINDOW_ID)
	RenderingServer.viewport_set_update_mode(view, RenderingServer.VIEWPORT_UPDATE_ALWAYS)


func _stop(message):
	printerr(message)
	quit(1)
