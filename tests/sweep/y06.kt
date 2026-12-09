// Interfaces with default methods, overriding a diamond, and calling a specific super.
interface Named {
    val name: String
    fun greet(): String = "hello $name"
}

interface Aged {
    val age: Int
    fun greet(): String = "age $age"
    fun isAdult(): Boolean = age >= 18
}

class Person(override val name: String, override val age: Int) : Named, Aged {
    override fun greet(): String = super<Named>.greet() + " / " + super<Aged>.greet()
}

class Robot(override val name: String) : Named {
    override fun greet(): String = "beep " + super.greet()
}

interface Logger {
    fun log(msg: String) = println("[log] $msg")
}

class Service(private val tag: String) : Logger {
    fun run(n: Int) {
        repeat(n) { i -> log("$tag step $i") }
    }
}

open class Base {
    open fun id(): String = "base"
    fun show(): String = "show ${id()}"
}

class Derived : Base() {
    override fun id(): String = "derived"
}

fun main() {
    val p = Person("ann", 30)
    println(p.greet())
    println(p.isAdult())
    val r = Robot("r2")
    println(r.greet())
    val named: Named = p
    println(named.greet())
    val list: List<Named> = listOf(p, r)
    println(list.map { it.name })
    Service("svc").run(2)
    println(Derived().show())
    println(Base().show())
    val anon = object : Aged {
        override val age: Int = 12
    }
    println(anon.isAdult())
    println(anon.greet())
    println(listOf<Any>(p, r).count { it is Aged })
}
