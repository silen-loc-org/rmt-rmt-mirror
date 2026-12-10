// kotlin.Result through map, fold, getOrElse, recover and mapCatching over a parser.
fun parseAge(text: String): Result<Int> = runCatching {
    val n = text.trim().toInt()
    require(n in 0..150) { "age out of range: $n" }
    n
}

fun parseAll(items: List<String>): List<Result<Int>> = items.map { parseAge(it) }

fun describe(r: Result<Int>): String = r.fold(
    onSuccess = { "ok($it)" },
    onFailure = { "err(${it.message})" },
)

fun half(n: Int): Result<Int> = if (n % 2 == 0) Result.success(n / 2) else Result.failure(IllegalStateException("odd $n"))

fun <T> firstSuccess(results: List<Result<T>>): Result<T>? = results.firstOrNull { it.isSuccess }

fun main() {
    val inputs = listOf("21", " 7 ", "abc", "200", "0")
    val results = parseAll(inputs)
    println(results)
    results.forEach { println(describe(it)) }
    val ok = results.filter { it.isSuccess }
    println(ok.map { it.getOrNull() })
    println(results.map { it.getOrElse { -1 } })
    println(results.map { it.getOrDefault(99) })
    println(results.count { it.isFailure })

    val doubled = results.map { r -> r.map { it * 2 } }
    println(doubled)
    val chained = parseAge("30").map { it + 1 }.mapCatching { if (it > 40) error("too old: $it") else it * 10 }
    println(chained)
    val failing = parseAge("999").map { it + 1 }
    println(failing.isFailure)
    println(failing.exceptionOrNull()?.message)
    val recovered = failing.recover { e -> if (e is IllegalArgumentException) 0 else -2 }
    println(recovered)
    println(parseAge("x").recover { -5 }.getOrThrow())
    println(half(10).map { it + 100 })
    println(half(7).map { it + 100 })
    println(half(8).recover { 3 })
    println(half(9).recover { 3 })
    println(half(12).mapCatching { it / (it - 6) })
    println(half(4).mapCatching { it / (it - 2) })
    val firstOk = firstSuccess(results)
    println(firstOk)
    println(firstSuccess(listOf(half(1), half(3))))
    println(Result.success("text").map { it.length })
    println(Result.success(listOf(1, 2)).map { it.sum() })
    val withNull: Result<String?> = Result.success(null)
    println(withNull)
    println(withNull.getOrNull() ?: "fallback")
    println(Result.success(3).getOrElse { 0 } + Result.failure<Int>(Exception("x")).getOrElse { 10 })
    println(Result.failure<String>(RuntimeException("boom")).fold({ it }, { "failed: ${it.message}" }))
    val pairs = listOf(Result.success(1 to 'a'), Result.success(2 to 'b'))
    println(pairs)
    println(pairs.map { it.getOrThrow().second })
    println(runCatching { listOf(1, 2, 3)[5] }.isFailure)
    println(runCatching { "12".toInt() }.getOrNull())
    println(runCatching { 1 }.onSuccess { println("seen $it") }.getOrNull())
}
