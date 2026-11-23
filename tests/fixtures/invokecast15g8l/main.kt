fun use(items: List<String>, pick: (String) -> Boolean): Boolean {
    println(items[0])
    return pick(items[1])
}

fun main() {
    println(use(listOf("a", "b")) { it == "b" })
}
