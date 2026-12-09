interface Animal { val name: String; fun sound(): String }
class Cat(override val name: String) : Animal { override fun sound() = "meow" }
fun main() { val a: Animal = Cat("tom"); println("${a.name}: ${a.sound()}") }
