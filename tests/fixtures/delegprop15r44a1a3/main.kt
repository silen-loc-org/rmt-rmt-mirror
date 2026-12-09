// A class property delegated to a Map (`by map`): its getter reads `MapsKt.getOrImplicitDefaultNullable`,
// its setter `Map.put`, keyed by the property's name (row 15r44a1a3).
class Settings(map: Map<String, Any?>) {
    val theme: String by map
    val volume: Int by map
    val big: Long by map
}

class Profile(store: MutableMap<String, Any?>) {
    var name: String by store
    var age: Int by store
    var score: Long by store
}

fun main() {
    val s = Settings(mapOf("theme" to "dark", "volume" to 7, "big" to 9L))
    println("${s.theme} ${s.volume + 1} ${s.big}")
    val backing = mutableMapOf<String, Any?>("name" to "ann", "age" to 30, "score" to 4L)
    val p = Profile(backing)
    p.name = "bob"
    p.age = p.age + 1
    p.score = 12L
    println("${p.name} ${p.age} ${p.score} $backing")
}
