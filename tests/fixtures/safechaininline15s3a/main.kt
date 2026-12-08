fun String.once(current: String?): String =
    current?.split(",")?.map(String::trim)?.toSet()?.plus(this)?.joinToString(", ") ?: this

fun main() {
    println("a".once("b, c"))
    println("a".once(null))
}
