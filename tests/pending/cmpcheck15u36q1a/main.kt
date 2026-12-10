fun main() {
    val cmp = Comparator<Int> { a, b -> b.compareTo(a) }
    println(listOf(1, 5, 3).sortedWith(cmp))
    val add = java.util.function.BiFunction<Int, Int, Int> { a, b -> a + b }
    println(add.apply(1, 2))
}
