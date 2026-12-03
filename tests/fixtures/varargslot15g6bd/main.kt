fun fileName(path: String): String = path.split("/").last().let { if (it.isBlank()) "unnamed" else it }

fun sizes(text: String): List<Int> = text.split(",").map { it.length }

fun main() {
    println(fileName("a/b/c.txt"))
    println(sizes("a,bb"))
}
