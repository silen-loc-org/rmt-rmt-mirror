// Nested lists: flatten, flatMap with indices, transpose by hand, partition, and destructured pairs.
fun transpose(m: List<List<Int>>): List<List<Int>> {
    if (m.isEmpty()) return emptyList()
    return m[0].indices.map { c -> m.map { row -> row[c] } }
}

fun main() {
    val matrix = listOf(listOf(1, 2, 3), listOf(4, 5, 6))
    println(transpose(matrix))
    println(matrix.flatten().filter { it % 2 == 1 })
    println(matrix.flatMapIndexed { r, row -> row.map { it * (r + 1) } })
    println(matrix.map { it.sum() }.zipWithNext { a, b -> b - a })
    val (evens, odds) = matrix.flatten().partition { it % 2 == 0 }
    println("$evens $odds")
    println(matrix.sumOf { row -> row.max() })
    val pairs = matrix[0].zip(matrix[1]).map { (a, b) -> a * b }
    println(pairs)
    println(matrix.reversed().first().take(2))
    println(matrix.drop(1).single().drop(1))
    println(matrix.take(1).flatten().dropLast(1))
    println(listOf(listOf<Int>(), listOf(9)).flatten())
    println(List(3) { i -> List(i) { it } })
    println(matrix.indexOfFirst { 5 in it })
    println(matrix.withIndex().map { (i, row) -> "$i:${row.last()}" })
    val nested = mapOf("a" to listOf(1, 2), "b" to listOf(3))
    println(nested.values.flatten().sum())
    println(nested.flatMap { (k, v) -> v.map { "$k$it" } })
    println(matrix.chunked(1) { it.first().first() })
    println(matrix.fold(0) { acc, row -> acc + row.count { it > 2 } })
}
