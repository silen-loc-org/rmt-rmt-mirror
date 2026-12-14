@JvmInline
value class Email(val raw: String)

fun validateEmail(s: String): Result<Email> =
    if ('@' in s) Result.success(Email(s)) else Result.failure(IllegalArgumentException("no @ in $s"))

fun main() {
    val email = validateEmail("e@y")
    println(email.recover { Email("fallback") })
    println(validateEmail("broken").recover { Email("fallback") })
    val emails = listOf("a@1", "b", "c@3").map { validateEmail(it) }
    println(emails.all { it.isSuccess })
    println(emails.filter { it.isSuccess }.map { it.recover { Email("x") }.isSuccess })
}
