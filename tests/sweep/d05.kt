// A pipeline of kotlin.Result values carrying value classes, passed through generic helpers.
@JvmInline
value class Token(val text: String)

sealed interface Step<out T> {
    data class Done<T>(val value: T) : Step<T>
    data class Retry(val reason: String) : Step<Nothing>
}

fun tokenize(src: String): Result<List<Token>> = runCatching {
    val parts = src.split(' ').filter { it.isNotEmpty() }
    check(parts.isNotEmpty()) { "empty input" }
    parts.map { Token(it) }
}

fun <T> Result<T>.orLog(tag: String): Result<T> {
    onFailure { println("[$tag] ${it.message}") }
    return this
}

fun <T, R> Result<T>.thenTry(f: (T) -> Result<R>): Result<R> = fold(onSuccess = f, onFailure = { Result.failure(it) })

fun countWords(tokens: List<Token>): Result<Int> = if (tokens.size > 5) Result.failure(IllegalArgumentException("too many: ${tokens.size}")) else Result.success(tokens.size)

fun attempt(src: String): Step<Int> {
    val r = tokenize(src).thenTry { countWords(it) }
    return if (r.isSuccess) Step.Done(r.getOrThrow()) else Step.Retry(r.exceptionOrNull()?.message ?: "?")
}

fun main() {
    val samples = listOf("alpha beta", "   ", "a b c d e f", "solo")
    for (s in samples) {
        val t = tokenize(s).orLog("tokenize")
        println(t)
        println(t.map { it.size })
        println(attempt(s))
    }
    val first = tokenize("x y")
    println(first.getOrNull())
    println(first.getOrNull()?.first())
    println(first.map { ts -> ts.map { it.text } })
    val pipeline = tokenize("red green").thenTry { ts -> Result.success(ts.last()) }
    println(pipeline)
    println(pipeline.getOrNull()?.text)
    val mixed: List<Result<Token>> = listOf(Result.success(Token("u")), Result.failure(Exception("bad")))
    println(mixed.map { it.isSuccess })
    println(mixed.first())
    println(mixed.last().exceptionOrNull())
    val steps = listOf<Step<Int>>(Step.Done(4), Step.Retry("slow"), Step.Done(9))
    println(steps)
    println(steps.filterIsInstance<Step.Done<Int>>().map { it.value })
    println(steps.map { if (it is Step.Done) it.value.toString() else "-" })
    val tokensOnly = samples.map { tokenize(it) }.filter { it.isSuccess }.map { it.getOrThrow() }
    println(tokensOnly)
    println(tokensOnly.flatten().map { it.text.length })
    println(Result.success(Token("kept")))
    println(Result.success(Token("kept")).getOrNull())
    val tokenOrNull: Token? = tokenize("q").getOrNull()?.firstOrNull()
    println(tokenOrNull)
    println(tokenOrNull?.text?.length)
    println(runCatching { Token("a").text + 1 }.getOrElse { "fallback" })
    println(Step.Retry("r") == Step.Retry("r"))
    println(Step.Done(Token("z")))
    println(Step.Done(listOf(Token("e"))).value)
}
