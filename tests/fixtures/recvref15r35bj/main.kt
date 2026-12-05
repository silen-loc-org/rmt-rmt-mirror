fun keep(list: List<String>): List<String>? = list.takeIf(List<String>::isNotEmpty)

fun main() {
    println(keep(listOf("a")))
    println(keep(emptyList()))
}
