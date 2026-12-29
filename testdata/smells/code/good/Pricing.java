final class Parcel {
    int kilos, distance, surcharge;
    int transport() {
        return this.kilos * this.distance + this.surcharge;
    }
}

final class Pricing {
    int fee;
    int quote(Parcel parcel) {
        return this.fee + parcel.transport();
    }
}
