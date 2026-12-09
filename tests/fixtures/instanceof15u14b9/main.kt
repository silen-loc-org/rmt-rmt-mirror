abstract class Animal(val name: String) { abstract fun sound(): String; fun speak() = "$name says ${sound()}" }
class Dog : Animal("Rex") { override fun sound() = "woof" }
fun main() { val a: Animal = Dog(); println(a.speak()); println(a is Dog) }
