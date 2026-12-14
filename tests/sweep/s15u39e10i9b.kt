// getOrNull of a Result over a nullable value class of the module, in a lambda, a safe read, an elvis and a parameter.
@JvmInline
value class Email(val raw: String)

data class Order(val id: Int, val email: Email)

fun validateEmail(s: String): Result<Email> =
    if ('@' in s) Result.success(Email(s)) else Result.failure(IllegalArgumentException("no @ in $s"))

fun buildOrder(id: Int, mail: String): Result<Order> = validateEmail(mail).map { e -> Order(id, e) }

fun firstRaw(e: Email?): String? = e?.raw

fun main() {
    val attempts = listOf(buildOrder(1, "ada@x"), buildOrder(2, "nobody"))
    println(attempts.map { it.getOrNull()?.id })
    val x = validateEmail("e@y").getOrNull()
    println(x)
    println(x?.raw)
    println(firstRaw(x))
    println(validateEmail("nope").getOrNull())
    val y = validateEmail("q@r").getOrNull() ?: Email("d")
    println(y.raw)
    println(x == null)
}
