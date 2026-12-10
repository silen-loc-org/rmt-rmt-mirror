// kotlin.Result folded and mapped through generic validators and value-class payloads.
@JvmInline
value class Email(val raw: String)

data class Order(val id: Int, val email: Email, val amount: Long)

fun validateEmail(s: String): Result<Email> =
    if ('@' in s) Result.success(Email(s)) else Result.failure(IllegalArgumentException("no @ in $s"))

fun validateAmount(n: Long): Result<Long> = when {
    n < 0 -> Result.failure(ArithmeticException("negative $n"))
    n > 1000 -> Result.failure(IllegalStateException("too big $n"))
    else -> Result.success(n)
}

fun buildOrder(id: Int, mail: String, amount: Long): Result<Order> =
    validateEmail(mail).mapCatching { e -> Order(id, e, validateAmount(amount).getOrThrow()) }

fun <T> summarize(results: List<Result<T>>): String {
    val oks = results.count { it.isSuccess }
    val errs = results.mapNotNull { it.exceptionOrNull()?.javaClass?.simpleName }
    return "ok=$oks errs=$errs"
}

fun <T> Result<T>.orDefault(d: T): T = getOrElse { d }

fun main() {
    val attempts = listOf(
        buildOrder(1, "ada@x", 250L),
        buildOrder(2, "nobody", 10L),
        buildOrder(3, "bo@x", -5L),
        buildOrder(4, "cy@x", 5000L),
    )
    attempts.forEach { println(it) }
    println(summarize(attempts))
    println(attempts.map { it.getOrNull()?.email })
    println(attempts.map { it.map { o -> o.amount * 2 }.orDefault(0L) })
    println(attempts.first().fold({ it.email.raw.length }, { -1 }))
    println(attempts[1].fold({ "order" }, { it.message ?: "?" }))
    println(attempts.mapNotNull { it.getOrNull()?.id })

    val email = validateEmail("e@y")
    println(email)
    println(email.map { it.raw })
    println(email.getOrNull()?.raw?.length)
    println(email.recover { Email("fallback") })
    println(validateEmail("broken").recover { Email("fallback") }.getOrThrow())
    println(validateEmail("broken").orDefault(Email("dflt")))
    println(validateAmount(2000L).exceptionOrNull()?.message)
    println(validateAmount(7L).map { it + 1 })
    println(validateAmount(-1L).fold({ "ok" }, { it.javaClass.simpleName }))

    val emails = listOf("a@1", "b", "c@3").map { validateEmail(it) }
    println(emails)
    println(emails.filter { it.isSuccess }.map { it.getOrThrow().raw })
    val allOk = emails.all { it.isSuccess }
    println(allOk)
    val combined: Result<List<Email>> = runCatching { emails.map { it.getOrThrow() } }
    println(combined.isFailure)
    println(combined.exceptionOrNull()?.message)
    println(runCatching { listOf(validateEmail("z@z").getOrThrow()) })
    println(Result.success(Email("direct")))
    println(Result.success(Order(9, Email("k@k"), 1L)).getOrNull()?.email)
    println(Result.failure<Email>(NullPointerException("npe")).isFailure)
    println(Result.success(1L).map { it.toInt() }.getOrDefault(0))
    println(Result.success(Email("t")).getOrDefault(Email("u")))
}
