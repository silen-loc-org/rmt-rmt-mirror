fun describe(r: Result<Int>): String = r.fold(onSuccess = { "ok($it)" }, onFailure = { "err(${it.message})" })

fun main() {
    println(describe(Result.success(3)))
    println(describe(Result.failure(IllegalStateException("bad"))))
}
