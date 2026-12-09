fun g(r: Result<Int>): Int = if (r.isSuccess) 1 else 0

fun r(): Result<Int> = Result.success(1)

fun n(x: Result<Int>?): Int = if (x == null) 0 else 1

fun main() {
    println(g(Result.success(3)))
    println(r().isSuccess)
    println(n(null))
}
