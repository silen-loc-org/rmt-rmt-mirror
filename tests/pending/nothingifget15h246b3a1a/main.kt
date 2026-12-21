class AppError(msg: String) : Exception(msg)

fun r4(c: Boolean): Int = if (c) runCatching { throw AppError("e") }.getOrThrow() else 3

fun r10(c: Boolean): Int {
    return if (c) runCatching { throw AppError("e") }.getOrThrow() else 3
}

fun s3(c: Boolean): Int {
    if (c) return runCatching { throw AppError("e") }.getOrThrow()
    return 3
}

fun main() {
    println(r4(false))
    println(r10(false))
    println(s3(false))
}
