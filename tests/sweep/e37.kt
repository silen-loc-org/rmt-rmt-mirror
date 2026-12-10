// Interface diamonds and default methods: two interfaces with the same default method, a class that resolves
// the conflict with super<A>.method(), a sealed interface hierarchy, an abstract class implementing an
// interface partly, and a delegating wrapper, all printed in a fixed order.
interface Walker {
    val legs: Int
    fun move(): String = "walk on $legs legs"
    fun speed(): Int = 4
}

interface Swimmer {
    fun move(): String = "swim"
    fun speed(): Int = 2
}

sealed interface Animal {
    val species: String
}

abstract class Base(override val species: String) : Animal {
    abstract fun sound(): String

    open fun intro(): String = "$species says ${sound()}"
}

class Duck : Base("duck"), Walker, Swimmer {
    override val legs: Int = 2

    override fun move(): String = "duck: " + super<Walker>.move() + " and " + super<Swimmer>.move()

    override fun speed(): Int = maxOf(super<Walker>.speed(), super<Swimmer>.speed())

    override fun sound(): String = "quack"
}

class Dog : Base("dog"), Walker {
    override val legs: Int = 4
    override fun sound(): String = "woof"
    override fun intro(): String = super.intro() + "!"
}

class Fish(private val tank: String) : Base("fish"), Swimmer {
    override fun sound(): String = "blub"
    override fun move(): String = "fish in $tank"
}

class LoudWalker(private val inner: Walker) : Walker by inner {
    override fun move(): String = inner.move().uppercase()
}

fun describeAll(animals: List<Animal>): List<String> = animals.map { a ->
    when (a) {
        is Base -> a.intro()
    }
}

fun main() {
    val duck = Duck()
    println(duck.move())
    println(duck.speed())
    println(duck.intro())
    val dog = Dog()
    println(dog.move())
    println(dog.speed())
    println(dog.intro())
    val fish = Fish("bowl")
    println(fish.move())
    println(fish.speed())
    println(fish.intro())
    val loud = LoudWalker(dog)
    println(loud.move())
    println(loud.legs)
    println(loud.speed())
    val walkers: List<Walker> = listOf(duck, dog, loud)
    println(walkers.map { it.legs })
    println(describeAll(listOf(duck, dog, fish)))
    println(listOf<Animal>(duck, fish).map { it.species })
    println(duck is Walker && duck is Swimmer)
    println(fish is Swimmer)
}
