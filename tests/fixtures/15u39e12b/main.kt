@JvmInline
value class Token(val text: String)

fun <T, R> Result<T>.thenTry(f: (T) -> Result<R>): Result<R> = fold(onSuccess = f, onFailure = { Result.failure(it) })

fun tokenize(src: String): Result<List<Token>> = runCatching { src.split(' ').map { Token(it) } }

fun chainInt(r: Result<Int>, f: (Int) -> Result<Int>): Result<Int> = r.thenTry(f)

fun chainTokens(r: Result<List<Token>>, f: (List<Token>) -> Result<Int>): Result<Int> = r.thenTry(f)

fun tokensOf(src: String): List<Token> = tokenize(src).getOrThrow()
