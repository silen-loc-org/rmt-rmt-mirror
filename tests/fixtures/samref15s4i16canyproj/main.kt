import java.util.Optional
class C4 { fun check3(x: Any?): Boolean = x == null }
fun main() {
    val c = C4()
    println(Optional.of("abc").filter(c::check3).isPresent)
}
