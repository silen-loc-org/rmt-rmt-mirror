// Non-inline lambdas of a top-level function-type value (through a typealias), of an extension, and of a
// function that returns a kotlin.Result: each is invokedynamic through LambdaMetafactory, with no class.
typealias Parser<T> = (String) -> Result<T>

val boolParser: Parser<Boolean> = { s ->
    Result.success(s.lowercase() == "yes")
}

val lengthParser: (String) -> Result<Int> = { s -> Result.success(s.length) }

fun <T> Parser<T>.orDefault(fallback: T): Parser<T> = { s ->
    val r = this(s)
    if (r.isSuccess) r else Result.success(fallback)
}

fun <T, R> Result<T>.andThen(f: (T) -> Result<R>): Result<R> = fold(onSuccess = f, onFailure = { Result.failure(it) })

fun countWords(text: String): Result<Int> = Result.success(text.split(' ').size)

fun main() {
    val safe = boolParser.orDefault(false)
    println(safe("yes").getOrNull())
    println(safe("maybe").getOrNull())
    println(lengthParser("four").getOrNull())
    println(Result.success("ab").andThen { countWords(it) }.getOrNull())
    println(Result.success("a b c").andThen { countWords(it) }.getOrNull())
}
