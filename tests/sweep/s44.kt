open class A { open fun name() = "A"; fun hello() = "hi " + name() }
class B : A() { override fun name() = "B/" + super.name() }
fun main() { println(B().hello()) }
