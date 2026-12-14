@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val n: Int)

@JvmInline
value class Token(val text: String)

fun mk(t: Token): Result<Token> = Result.success(t)

fun bad(msg: String): Result<Token> = Result.failure(IllegalStateException(msg))

fun main() {
    val a = Sku("apple")
    val p = a to Qty(4)
    println(p)
    println(p.first.code)
    println(p.second.n)
    println(mk(Token("x")))
    println(bad("no"))
    val r = Result.success(Token("kept"))
    println(r.isSuccess)
}
