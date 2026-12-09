// Row 15u35b: `super.greet()` from a class to an interface's default method, and `super<Named>.greet()`.
// The call names the interface with an `InterfaceMethodref` (`invokespecial Named.greet`).
interface Named {
    val name: String
    fun greet(): String = "hello $name"
}

interface Aged {
    val age: Int
    fun greet(): String = "age $age"
}

class Robot(override val name: String) : Named {
    override fun greet(): String = "beep " + super.greet()
}

class Person(override val name: String, override val age: Int) : Named, Aged {
    override fun greet(): String = super<Named>.greet() + " / " + super<Aged>.greet()
}

fun main() {
    println(Robot("r2").greet())
    println(Person("ann", 30).greet())
}
