fun parse(s: String): Result<Int> = if (s.isEmpty()) Result.failure(RuntimeException("empty")) else Result.success(s.length)

fun top(r: Result<Int>, f: Result<Int>) {
    println(r.getOrElse { 9 })
    println(f.getOrElse { -1 })
}

fun main() {
    val r = parse("abc")
    val f = parse("")
    top(r, f)
    val results = listOf(r, f)
    println(results.map { it.getOrElse { 9 } })
    println(results.map { it.getOrElse { -1 } })
}
