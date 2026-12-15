// Result.fold with two inlined lambdas in the two branches of its body, and a getOrElse (row 15u44b).
fun describe(r: Result<Int>): String = r.fold(onSuccess = { "ok($it)" }, onFailure = { "err(${it.message})" })

fun pick(r: Result<Int>): Int = r.fold(onSuccess = { it * 2 }, onFailure = { -1 })

fun main() {
    println(describe(Result.success(3)))
    println(describe(Result.failure(IllegalStateException("bad"))))
    println(pick(Result.success(21)))
    println(pick(Result.failure(RuntimeException("x"))))
}
