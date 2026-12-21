@JvmInline
value class Email(val text: String)

fun show(e: Email?): String = "s=$e"

fun main() {
    val mail = ArrayList<Email>()
    mail.add(Email("a@b.c"))
    val e: Email? = mail.get(0)
    println(e)
    println(show(e))
}
