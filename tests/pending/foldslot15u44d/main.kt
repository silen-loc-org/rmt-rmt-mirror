// `Result.fold` (@InlineOnly) over a `Result<Int>`: the `onSuccess` and `onFailure` lambdas are in the two branches of
// one `if`, so the `onFailure` lambda's `it` and marker take the slots of the `onSuccess` lambda's (row 15u44d).
fun show(r: Result<Int>): String {
    return r.fold({ "value $it" }, { "error" })
}

fun describe(r: Result<Int>): String {
    val s = r.fold({ "value $it" }, { "error ${it.message}" })
    return s
}

fun main() {
    val r = Result.success(3)
    println(show(r))
    println(r.fold({ "value $it" }, { "error" }))
    println(describe(Result.failure(IllegalStateException("x"))))
}
