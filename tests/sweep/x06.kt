open class A { open fun f() = "A"; fun g() = "g" + f() }
open class B : A() { override fun f() = "B" + super.f() }
class C : B() { override fun f() = "C" + super.f() }
fun main() { println(C().g()); println(B().g()) }
