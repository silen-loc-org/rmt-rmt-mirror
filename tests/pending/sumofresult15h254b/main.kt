fun main() {
    val rs = listOf(Result.success(4), Result.failure<Int>(IllegalStateException("x")))
    println(rs.sumOf { it.getOrDefault(0) })
}
