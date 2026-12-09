fun cmp(a: String, b: String): Int = a.length - b.length

fun main() {
    val list = mutableListOf("bb", "a")
    java.util.Collections.sort(list, ::cmp)
    println(list)
    list.sortWith(::cmp)
    println(list)
}
