class AppError(msg: String) : Exception(msg)

fun topFold(): Int = Result.failure<Int>(IllegalStateException("top")).fold(onSuccess = { it }, onFailure = { -2 })

fun nestedThrow(): Boolean {
    val r = runCatching { runCatching { throw AppError("deep") }.getOrThrow() }
    return r.isFailure
}

fun main() {
    println(topFold())
    println(nestedThrow())
    listOf("a").forEach { s -> println(Result.failure<Int>(IllegalStateException(s)).fold(onSuccess = { it }, onFailure = { -2 })) }
    listOf("b").forEach { s -> println(Result.success(s.length).fold(onSuccess = { it + 10 }, onFailure = { -2 })) }
    listOf("c").forEach { s -> println(runCatching { 1 }.getOrElse { 0 }) }
    listOf("d").forEach { s -> println(runCatching { s.length }.mapCatching { it + 1 }.getOrElse { -3 }) }
    listOf("e").forEach { s -> println(Result.failure<Int>(IllegalStateException(s)).recover { 7 }.getOrThrow()) }
    listOf("f").forEach { s -> println(runCatching { runCatching { throw AppError(s) }.getOrThrow() }.isFailure) }
}
