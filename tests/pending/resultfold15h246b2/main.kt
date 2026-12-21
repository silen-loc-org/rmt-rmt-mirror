class AppError(msg: String) : Exception(msg)

fun topFold(): Int = Result.failure<Int>(IllegalStateException("top")).fold(onSuccess = { it }, onFailure = { -2 })

fun plainFold() {
    println(Result.failure<Int>(IllegalStateException("plain")).fold(onSuccess = { it }, onFailure = { -2 }))
}

fun getOrThrowOne() {
    val v = runCatching { 1 }.getOrThrow()
    println(v)
}

fun main() {
    println(topFold())
    plainFold()
    getOrThrowOne()
    listOf("a").forEach { s -> println(Result.failure<Int>(IllegalStateException(s)).fold(onSuccess = { it }, onFailure = { -2 })) }
    listOf("b").forEach { s -> println(runCatching { 1 }.getOrElse { 0 }) }
    listOf("c").forEach { s -> println(runCatching { s.length }.mapCatching { it + 1 }.getOrElse { -3 }) }
    listOf("d").forEach { s -> println(Result.failure<Int>(IllegalStateException(s)).recover { 7 }.getOrThrow()) }
}
