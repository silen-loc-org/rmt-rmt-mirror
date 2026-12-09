abstract class Animal(val n: String) { abstract fun sound(): String; fun speak() = "$n says ${sound()}" }
class Dog : Animal("dog") { override fun sound() = "woof" }
fun main() { println(Dog().speak()) }
