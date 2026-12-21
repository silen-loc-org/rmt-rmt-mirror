class AppError(m: String) : Exception(m)

inline fun fail(): Nothing = throw AppError("w")

fun p2(): Int = runCatching { throw AppError("x") }.getOrThrow()

fun p3(): Int {
    return runCatching { throw AppError("y") }.getOrThrow()
}

fun p4(): Int {
    val x: Int = runCatching { throw AppError("z") }.getOrThrow()
    return x
}

fun p5(): Int = fail()

fun p6(): Int = error("x")

fun stop(): Nothing = throw AppError("v")

fun p7(): Int = stop()

fun p8(): Int {
    return stop()
}

fun main() {
    val fs = listOf<() -> Int>({ p2() }, { p3() }, { p4() }, { p5() }, { p6() }, { p7() }, { p8() })
    for (f in fs) {
        try {
            println(f())
        } catch (e: Throwable) {
            println(e.toString())
        }
    }
}
