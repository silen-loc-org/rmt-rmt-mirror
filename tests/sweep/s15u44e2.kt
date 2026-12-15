// Non-inline lambdas that return kotlin.Result (through a typealias, an extension and a generic helper): each is an
// invokedynamic, and its Result is boxed on return. Runs the failure paths too.
typealias Parser<T> = (String) -> Result<T>

val intParser: Parser<Int> = { s -> s.trim().toIntOrNull()?.let { Result.success(it) } ?: Result.failure(IllegalArgumentException("not an int: '$s'")) }

val boolParser: Parser<Boolean> = { s -> Result.success(s.lowercase() == "yes") }

val strictParser: Parser<Boolean> = { s ->
    if (s == "yes" || s == "no") Result.success(s == "yes") else Result.failure(IllegalArgumentException("bad '$s'"))
}

fun <T> Parser<T>.orDefault(fallback: T): Parser<T> = { s ->
    val r = this(s)
    if (r.isSuccess) r else Result.success(fallback)
}

fun <T, R> Result<T>.andThen(f: (T) -> Result<R>): Result<R> = fold(onSuccess = f, onFailure = { Result.failure(it) })

fun countWords(text: String): Result<Int> = Result.success(text.split(' ').size)

fun main() {
    val safe = intParser.orDefault(-1)
    println(safe("42").getOrNull())
    println(safe("x").getOrNull())
    println(boolParser("YES").getOrNull())
    println(strictParser("no").getOrNull())
    println(strictParser("maybe").isFailure)
    println(strictParser("maybe").exceptionOrNull()?.message)
    println(Result.success("a b c").andThen { countWords(it) }.getOrNull())
    println(Result.failure<String>(IllegalStateException("boom")).andThen { countWords(it) }.isFailure)
}
