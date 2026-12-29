# 0023. Folders in Shared Files

Accepted for v10. Extends [ADR 0010](0010-shared-files-library.md), whose rules for listing, removing and storing files still hold. Replaces its points 2 and 7 where they say that a channel is the only folder and describe the window.

## Context

A file's only place was its channel. A channel with a few hundred files was one long list, and uploading a folder lost its structure. The browser filtered this list by channel and by type, but it had no notion of being somewhere: no path, no way back, and nowhere to move a file to.

## Decision

1. **Channels are the top level, folders nest below them.** A `folders` row has a channel and an optional parent. An attachment has an optional `folder_id`. A place on the wire is a `FilesPlace { channel_id, folder_id }`. Folders are up to 12 deep, and a server holds up to 5,000.
2. **Files from chat stay apart.** What is only attached to a message is listed under *Posted in chat* of its channel. Moving such a file into a folder publishes it to the library, and the message keeps it. The file then has a channel of its own, so `message_channel_id` says where the message is.
3. **Everyone fills, owners change.** Anyone may make a folder and put files into any folder. Only its creator or an admin may rename, move or delete a folder, and only its uploader or an admin may move a file. The server enforces this (`can_manage_folder`, `can_manage_shared_file`).
4. **Deleting a folder never deletes other people's files.** By default its content moves up to where the folder was. If the person asks to delete the files too, only files that they could delete one by one are deleted. The others move up.
5. **Names are unique in a place, whatever their case,** so a downloaded folder can be written to any disk. Making a folder that exists fails, except when a folder is uploaded: then files go into the one that is there.
6. **One listing.** `List` is answered with all folders and then all files. The client holds both and computes paths, counts and sizes itself. Changes are pushed as `FolderUpsert`. After deleting a folder, or moving many files, the server sends `Resync` instead of one event for each file.
7. **Names are encrypted** like file names, bound to the domain `mumina/folder/1` and the folder's ID. The shape of the tree is plain metadata.
8. **The browser works like a file manager:** a folder tree, a path, back and forward, folders before files, search below the open folder, several selected items, dragging onto folders, menus, and undo for moves. Phones use the same view with one pane at a time.
9. **Protocol.** v10 was not released yet, so this is part of it.

## Consequences

- Libraries from before v10 keep all files, at the top level of their channels.
- The web version shows files grouped by folder. It cannot change folders.
- Clients load the whole tree. That is fine for the few thousand files a small group has.
- Access is not decided by folder: everyone connected can still see and download everything.
