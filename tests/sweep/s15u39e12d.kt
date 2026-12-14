// `to` over value classes of the module (receiver and argument), and `Result.success` / `Result.failure`
// of a value class, one level deep.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val n: Int)

@JvmInline
value class Token(val text: String)

fun wrap(t: Token): Result<Token> = Result.success(t)

fun refuse(msg: String): Result<Token> = Result.failure(IllegalStateException(msg))

fun main() {
    val a = Sku("apple")
    val b = Sku("pear")
    val p = a to Qty(4)
    println(p)
    println(p.first.code)
    println(p.second.n)
    val q = Qty(2) to b
    println(q.second.code)
    println(a to b)
    println(wrap(Token("x")))
    println(refuse("no"))
    println(wrap(Token("y")).isSuccess)
    println(refuse("z").isFailure)
}
