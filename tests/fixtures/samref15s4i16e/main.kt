import java.util.Optional

fun cmp(a: String, b: String): Int = a.length - b.length

fun isLong(s: String): Boolean = s.length > 2

fun sorted(): List<String> {
    val l = mutableListOf("ccc", "a", "bb")
    l.sortWith(::cmp)
    return l
}

fun collectionsSort(): List<String> {
    val l = mutableListOf("ccc", "a", "bb")
    java.util.Collections.sort(l, ::cmp)
    return l
}

fun filtered(): Optional<String> = Optional.of("abcd").filter(::isLong)

fun removed(): List<String> {
    val l = mutableListOf("ab", "abcd")
    l.removeIf(::isLong)
    return l
}

fun main() {
    println(sorted())
    println(collectionsSort())
    println(filtered())
    println(removed())
}
