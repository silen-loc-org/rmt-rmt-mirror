// A non-null `kotlin.Result` receiver of `also` given as an argument (child row 15u39c1a1a): the inlined `also` returns
// the receiver's box, and the argument of `println` boxes it again, so `Success(Success(x))` is printed where kotlinc
// prints `Success(x)`. The receiver's box is kept because `also` returns it (`boxed_result_receiver`), and the call's
// non-null `Result` value is not unboxed where it is used.
fun alsoOk(r: Result<String>) {
    println(r.also { println(it.getOrNull()) })
}
fun main() {
    alsoOk(Result.success("x"))
    alsoOk(Result.failure<String>(IllegalStateException("bad")))
}
