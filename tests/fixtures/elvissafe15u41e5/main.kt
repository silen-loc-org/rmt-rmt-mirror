fun describeAll(items: List<*>): String =
    items.joinToString(prefix = "<", postfix = ">") { it?.toString() ?: "null" }

fun main() {
    println(describeAll(listOf(1, null, "x")))
}
