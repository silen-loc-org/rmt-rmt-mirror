@JvmInline
value class Id(val v: Int)

@JvmInline
value class Tag(val code: Long)

@JvmInline
value class Email(val text: String) {
    val domain: String get() = text.substringAfter('@', "")
}

fun take(i: Id): Int = i.v

fun domainOf(e: Email): String = e.domain

class Registry {
    private val byId = HashMap<Id, Email>()

    fun register(id: Id, email: Email): Boolean {
        return byId.put(id, email) == null
    }
}

fun main() {
    val al = ArrayList<Id>()
    al.add(Id(1))
    al.add(Id(2))
    println(take(al.get(0)))
    println(al.get(1).v)
    val n: Id? = al.get(0)
    println(n)
    println(al.get(1))

    val m = HashMap<String, Id>()
    m.put("a", Id(1))
    val old: Id? = m.put("a", Id(2))
    println(old)
    m.put("a", Id(3))
    println(m.get("a"))

    val s = HashMap<Id, String>()
    s.put(Id(1), "one")
    println(s.get(Id(1)))

    val tags = ArrayList<Tag>()
    tags.add(Tag(5L))
    println(tags.get(0).code)

    val mail = ArrayList<Email>()
    mail.add(Email("a@b.c"))
    println(mail.get(0).text)
    println(domainOf(mail.get(0)))

    val reg = Registry()
    println(reg.register(Id(7), Email("x@y.z")))
    println(reg.register(Id(7), Email("q@r.s")))
}
