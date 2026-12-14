@JvmInline
value class Email(val raw: String)

data class Order(val id: Int, val email: Email)

fun validateEmail(s: String): Result<Email> =
    if ('@' in s) Result.success(Email(s)) else Result.failure(IllegalArgumentException("no @ in $s"))

fun buildOrder(id: Int, mail: String): Result<Order> =
    validateEmail(mail).mapCatching { e -> Order(id, e) }

fun main() {
    val ok = buildOrder(1, "ada@x")
    val bad = buildOrder(2, "nobody")
    println(ok)
    println(bad.isFailure)
    println(validateEmail("q@w").mapCatching { e -> e.raw.length })
    println(validateEmail("q").mapCatching { e -> e.raw.length }.exceptionOrNull()?.message)
}
