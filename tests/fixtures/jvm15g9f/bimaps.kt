package p

object Mappings {
    inline fun <reified T : Enum<T>> loose(): (String) -> T = { text -> enumValues<T>().first { it.name.equals(text, true) } }
}
