class Node(val next: Node?, val name: String?)

fun group(r: Regex, s: String, i: Int): String = r.matchEntire(s)?.groupValues?.get(i)!!

fun groupOrNull(r: Regex, s: String, i: Int): String? = r.matchEntire(s)?.groupValues?.get(i)

fun single(xs: List<String>?, i: Int): String? = xs?.get(i)

fun size(r: Regex, s: String): Int? = r.matchEntire(s)?.groupValues?.size

fun value(r: Regex, s: String): String = r.matchEntire(s)?.value!!

fun third(n: Node?): String? = n?.next?.next?.name

fun elvis(n: Node?): String = n?.next?.name ?: "none"

fun length(n: Node?): Int = n?.next?.name?.length ?: 0

fun main() {
    val r = Regex("(a+)")
    println(group(r, "aa", 1))
    println(groupOrNull(r, "b", 1))
    println(single(listOf("a"), 0))
    println(size(r, "aa"))
    println(value(r, "aa"))
    val n = Node(Node(Node(null, "c"), "b"), "a")
    println(third(n))
    println(elvis(n))
    println(length(n))
}
