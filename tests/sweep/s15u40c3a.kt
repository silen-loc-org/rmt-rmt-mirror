@JvmInline
value class Id(val v: Int)

@JvmInline
value class Tag(val code: Long)

@JvmInline
value class Email(val text: String)

fun main() {
    val al = ArrayList<Id>()
    al.add(Id(1))
    al.add(Id(2))
    println("t ${al.get(1)}")
    println("${al.get(0)}")
    println("a${al.get(0)}b${al.get(1)}")

    val tags = ArrayList<Tag>()
    tags.add(Tag(5L))
    println("tag ${tags.get(0)} end")
    println("${tags.get(0)}")

    val mail = ArrayList<Email>()
    mail.add(Email("a@b.c"))
    println("m ${mail.get(0)}")
    println("${mail.get(0)}")
    println("a${al.get(0)}b${mail.get(0)}")

    val vec = java.util.Vector<Id>()
    vec.add(Id(3))
    println("v ${vec.get(0)} w")
    println("${vec.get(0)}")

    val dq = java.util.ArrayDeque<Id>()
    dq.add(Id(4))
    println("d ${dq.peek()} e")

    val m = HashMap<String, Id>()
    m.put("a", Id(5))
    println("${m.get("a")}")
    println("m ${m.get("a")} f")
}
