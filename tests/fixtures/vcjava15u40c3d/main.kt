@JvmInline
value class Id(val v: Int)

@JvmInline
value class Email(val text: String) {
    val domain: String get() = text.substringAfter('@', "")
}

fun first(al: ArrayList<Id>): Id = al.get(0)

fun main() {
    val mail = ArrayList<Email>()
    mail.add(Email("a@b.c"))
    println(mail.get(0).domain)
    val d = mail.get(0).domain
    println(d)

    val al = ArrayList<Id>()
    al.add(Id(1))
    println(listOf(al.get(0)))
    println(first(al).v)
}
