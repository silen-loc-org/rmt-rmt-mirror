// `Result.fold` with a function value as `onSuccess` (the join of a generic `thenTry`), then `getOrThrow` of its value.
@JvmInline
value class Token(val text: String)

fun tokenize(src: String): Result<List<Token>> = runCatching { src.split(' ').filter { it.isNotEmpty() }.map { Token(it) } }

fun <T, R> Result<T>.thenTry(f: (T) -> Result<R>): Result<R> = fold(onSuccess = f, onFailure = { Result.failure(it) })

fun half(n: Int): Result<Int> = if (n % 2 == 0) Result.success(n / 2) else Result.failure(IllegalArgumentException("odd $n"))

fun chain(n: Int): Result<Int> = Result.success(n).thenTry { half(it) }

fun keep(r: Result<List<Token>>): List<Token> = r.getOrThrow()

fun countTokens(src: String): Int {
    val r = tokenize(src).thenTry { Result.success(it.size) }
    return r.getOrThrow()
}

fun tokens(src: String): List<Token> = keep(tokenize(src).thenTry { Result.success(it) })

fun main() {
    println(chain(4))
    println(chain(3))
    println(countTokens("a b c"))
    println(tokens("x y"))
    println(tokens("").size)
    println(chain(8).getOrNull())
}
