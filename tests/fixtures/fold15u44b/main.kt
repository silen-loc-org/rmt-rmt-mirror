// Result.fold with two inlined lambdas in the two branches of its body: both `it` share a slot (row 15u44b).
fun describe(r: Result<Int>): String = r.fold(onSuccess = { "ok($it)" }, onFailure = { "err(${it.message})" })

fun main() {
    println(describe(Result.success(1)))
}
