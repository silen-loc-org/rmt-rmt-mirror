fun String.sty(): String = this + "!"

fun f(a: Any?, b: Any?, c: Any?): List<String> = listOf(a.toString(), b.toString(), c.toString())

class Node {
    val children = sortedMapOf<String, Node>(String.CASE_INSENSITIVE_ORDER)

    fun none(): List<String> =
        children.flatMap { (s, n) -> f(s, n, null) }

    fun one(x: String): List<String> =
        children.flatMap { (s, n) -> f(s, n, x) }

    fun two(x: String, y: String): List<String> =
        children.flatMap { (s, n) -> f(s, x, y) }

    fun three(x: String, y: String, z: String): List<String> =
        children.flatMap { (s, n) -> f(x, y, z) }

    fun threePlain(x: String, y: String, z: String): List<String> =
        children.flatMap { e -> f(x, y, z) }

    fun four(x: String, y: String, z: String, w: String): List<String> =
        children.flatMap { e -> f(x, y, z + w) }

    fun lines(depth: Int, escape: String, style: (String) -> String): List<String> =
        children.flatMap { (segment, child) ->
            listOf(segment.sty() + escape) +
                child.lines(depth + 1, escape, style)
        }
}

fun main() {
    val n = Node()
    n.children["a"] = Node()
    println(n.three("x", "y", "z") + n.lines(0, "e") { it })
}
