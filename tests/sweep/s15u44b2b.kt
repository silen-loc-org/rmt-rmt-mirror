fun describe(r: Result<Int>): String = r.fold(onSuccess = { "ok($it)" }, onFailure = { "err(${it.message})" })

fun label(r: Result<String>): String = r.fold(onSuccess = { it.uppercase() }, onFailure = { "none" })

fun main() {
    println(describe(Result.success(3)))
    println(describe(Result.failure(IllegalStateException("bad"))))
    println(label(Result.success("abc")))
    println(label(Result.failure(IllegalStateException("bad"))))
}
