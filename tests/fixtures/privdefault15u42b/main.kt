@JvmInline
value class Email(val address: String)

class Box(val to: Email, val priority: Int = 0) {
    override fun toString(): String = "${to.address}/$priority"
}

fun main() {
    println(Box(Email("a@x")))
    println(Box(Email("b@x"), 2))
    println(Box(Email("c@x"), priority = 7))
}
