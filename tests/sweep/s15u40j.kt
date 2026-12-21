// Value class parameters with defaults in a constructor: the public path (rows 15u40j, 15u42b).
@JvmInline
value class Email(val address: String)

@JvmInline
value class Age(val years: Int)

class Account(val owner: Email, val limit: Int = 100, val tag: String = "none") {
    fun describe(): String = "${owner.address}/$limit/$tag"
}

class Box<T>(val age: Age, val item: T, val weight: Int = 1)

fun main() {
    val a = Account(Email("a@x"))
    val b = Account(Email("b@x"), 5)
    val c = Account(Email("c@x"), 7, "vip")
    println(a.describe())
    println(b.describe())
    println(c.describe())
    val boxes = listOf(Box(Age(3), "x"), Box(Age(4), 2.5, 9))
    println(boxes.map { it.age.years + it.weight })
    println(boxes[1].item)
}
