fun less(): Boolean = "abc" < "abd"

fun greater(): Boolean = "abc" > "abd"

fun atLeast(): Boolean = "b" >= "a"

fun same(): Boolean = "abc" == "abc"

fun differ(): Boolean = "abc" != "abd"

fun prefix(): Int = "abc".compareTo("ab")

fun letters(): Int = "a".compareTo("z")

fun upper(): Int = "Z".compareTo("a")

fun empty(): Int = "".compareTo("abc")

fun chars(): Int = 'a'.compareTo('z')

fun charSame(): Int = 'q'.compareTo('q')

fun main() {
    println(less())
    println(greater())
    println(atLeast())
    println(same())
    println(differ())
    println(prefix())
    println(letters())
    println(upper())
    println(empty())
    println(chars())
    println(charSame())
    println("b".compareTo("a"))
    println("Abc".equals("abc", ignoreCase = true))
    println("abc".startsWith("ab"))
}
