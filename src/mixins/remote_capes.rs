fn head(game: &mut Game<'_>) {
    let players: Vec<(usize, u128, Option<String>)> = {
        if game.remote.is_none() {
            return;
        }
        game.mobs
            .iter()
            .enumerate()
            .filter(|(_, mob)| &*mob.kind.id == "minecraft:player")
            .filter_map(|(index, mob)| {
                let uuid = game.remote_player_uuid(mob.id)?;
                let name = game
                    .remote
                    .as_ref()
                    .and_then(|remote| remote.level_player(mob.id as i32))
                    .and_then(|(_, name)| name);
                Some((index, uuid, name.map(str::to_owned)))
            })
            .collect()
    };
    let mut restore = false;
    for (index, uuid, name) in players {
        match custom_capes::remote_cape(uuid, name.as_deref()) {
            custom_capes::RemoteCape::Ready(sprite) => {
                if game.show_skin(&sprite) {
                    if game.mobs[index].cape.as_deref() != Some(sprite.as_str()) {
                        game.mobs[index].cape = Some(sprite);
                    }
                    continue;
                }
                let Some(image) = custom_capes::remote_cape_image(&sprite) else {
                    continue;
                };
                game.store_skin(sprite.clone(), image);
                if game.show_skin(&sprite) {
                    game.mobs[index].cape = Some(sprite);
                }
            }
            custom_capes::RemoteCape::Pending => {}
            custom_capes::RemoteCape::Absent => {
                if game.mobs[index]
                    .cape
                    .as_deref()
                    .is_some_and(|cape| cape.starts_with("capes/custom_capes/"))
                {
                    restore = true;
                }
            }
        }
    }
    if restore {
        game.update_remote_skins();
    }
}
