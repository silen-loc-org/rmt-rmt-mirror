class Box(val path: String)

fun Box.append(more: String?): Box =
    if (more.isNullOrBlank()) {
        this
    } else {
        Box(path.removeSuffix("/") + "/" + more.removePrefix("/"))
    }

fun empty(s: String?): Boolean = s.isNullOrEmpty()

fun main() {
    println(Box("a").append("b").path)
    println(empty(null))
}
